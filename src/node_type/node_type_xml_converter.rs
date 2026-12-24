//! Upstream: jackalope/jackalope src/Jackalope/NodeType/NodeTypeXmlConverter.php

use php2rs_compatibility_tools::dom::{Document, NodeId};
use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_phpcr_phpcr::PropertyType;
use php2rs_phpcr_phpcr::version::OnParentVersionAction;

use crate::Helper;
use crate::node_type::{
    ItemDefinitionData, NodeDefinitionData, NodeTypeData, PropertyDefinitionData,
};

const DEFAULT_PRIMARY_NODE: &str = "nt:base";

/// Reads the XML that Jackrabbit has for node types.
#[derive(Debug, Clone, Copy)]
pub struct NodeTypeXmlConverter;

#[expect(clippy::unused_self, reason = "a method of an object, as upstream")]
impl NodeTypeXmlConverter {
    /// The data that all item definitions have.
    pub fn get_item_definition_from_xml(
        self,
        document: &Document,
        node: NodeId,
    ) -> Result<ItemDefinitionData, Thrown> {
        Ok(ItemDefinitionData {
            declaring_node_type: Some(document.get_attribute(node, "declaringNodeType").to_owned()),
            name: Some(document.get_attribute(node, "name").to_owned()),
            is_auto_created: Helper::get_bool_attribute(document, node, "autoCreated")?,
            is_mandatory: Helper::get_bool_attribute(document, node, "mandatory")?,
            is_protected: Helper::get_bool_attribute(document, node, "protected")?,
            on_parent_version: OnParentVersionAction::value_from_name(
                document.get_attribute(node, "onParentVersion"),
            )?,
        })
    }

    /// The data of a `propertyDefinition` element.
    pub fn get_property_definition_from_xml(
        self,
        document: &Document,
        node: NodeId,
    ) -> Result<PropertyDefinitionData, Thrown> {
        Ok(PropertyDefinitionData {
            item: self.get_item_definition_from_xml(document, node)?,
            required_type: PropertyType::value_from_name(
                document.get_attribute(node, "requiredType"),
            )?,
            is_multiple: Helper::get_bool_attribute(document, node, "multiple")?,
            is_full_text_searchable: Helper::get_bool_attribute(
                document,
                node,
                "fullTextSearchable",
            )?,
            is_query_orderable: Helper::get_bool_attribute(document, node, "queryOrderable")?,
            value_constraints: texts(document, node, "valueConstraints", "valueConstraint"),
            available_query_operators: texts(
                document,
                node,
                "availableQueryOperators",
                "availableQueryOperator",
            ),
            default_values: texts(document, node, "defaultValues", "defaultValue")
                .into_iter()
                .map(Value::from)
                .collect(),
        })
    }

    /// The data of a `childNodeDefinition` element.
    pub fn get_node_definition_from_xml(
        self,
        document: &Document,
        node: NodeId,
    ) -> Result<NodeDefinitionData, Thrown> {
        let mut required = texts(
            document,
            node,
            "requiredPrimaryTypes",
            "requiredPrimaryType",
        );
        if required.is_empty() {
            required.push(DEFAULT_PRIMARY_NODE.to_owned());
        }
        Ok(NodeDefinitionData {
            item: self.get_item_definition_from_xml(document, node)?,
            allows_same_name_siblings: Helper::get_bool_attribute(
                document,
                node,
                "sameNameSiblings",
            )?,
            default_primary_type_name: not_empty(document, node, "defaultPrimaryType"),
            required_primary_type_names: Some(required),
        })
    }

    /// The data of a `nodeType` element.
    pub fn get_node_type_definition_from_xml(
        self,
        document: &Document,
        node: NodeId,
    ) -> Result<NodeTypeData, Thrown> {
        Ok(NodeTypeData {
            name: document.get_attribute(node, "name").to_owned(),
            is_abstract: Helper::get_bool_attribute(document, node, "isAbstract")?,
            is_mixin: Helper::get_bool_attribute(document, node, "isMixin")?,
            is_queryable: Helper::get_bool_attribute(document, node, "isQueryable")?,
            has_orderable_child_nodes: Helper::get_bool_attribute(
                document,
                node,
                "hasOrderableChildNodes",
            )?,
            primary_item_name: not_empty(document, node, "primaryItemName"),
            declared_super_type_names: texts(document, node, "supertypes", "supertype"),
            declared_property_definitions: elements(document, node, "propertyDefinition")
                .map(|definition| self.get_property_definition_from_xml(document, definition))
                .collect::<Result<_, _>>()?,
            declared_node_definitions: elements(document, node, "childNodeDefinition")
                .map(|definition| self.get_node_definition_from_xml(document, definition))
                .collect::<Result<_, _>>()?,
        })
    }

    /// The data of all node types in a document.
    pub fn get_node_types_from_xml(self, document: &Document) -> Result<Vec<NodeTypeData>, Thrown> {
        elements(document, document.root(), "nodeTypes")
            .flat_map(|types| elements(document, types, "nodeType"))
            .map(|node_type| self.get_node_type_definition_from_xml(document, node_type))
            .collect()
    }
}

/// The child elements with this name, as the XPath `$name` finds them.
fn elements<'a>(
    document: &'a Document,
    node: NodeId,
    name: &'a str,
) -> impl Iterator<Item = NodeId> + 'a {
    document
        .children(node)
        .iter()
        .copied()
        .filter(move |&child| document.node_name(child) == name)
}

/// The texts that the XPath `$group/$name` finds.
fn texts(document: &Document, node: NodeId, group: &str, name: &str) -> Vec<String> {
    elements(document, node, group)
        .flat_map(|group| elements(document, group, name))
        .map(|element| document.text_content(element))
        .collect()
}

fn not_empty(document: &Document, node: NodeId, attribute: &str) -> Option<String> {
    let value = document.get_attribute(node, attribute);
    (!value.is_empty()).then(|| value.to_owned())
}
