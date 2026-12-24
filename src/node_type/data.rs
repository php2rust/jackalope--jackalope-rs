//! The data of node types as a transport gives them.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::Value;

/// The data of a node type, for which PHP uses an array.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the keys of the array of upstream"
)]
#[derive(Debug, Clone, Default)]
pub struct NodeTypeData {
    /// The name of the node type.
    pub name: String,
    /// Whether no node can have this type itself.
    pub is_abstract: bool,
    /// Whether the type is added to nodes that have another primary type.
    pub is_mixin: bool,
    /// Whether queries find nodes of this type.
    pub is_queryable: bool,
    /// Whether the child nodes have an order.
    pub has_orderable_child_nodes: bool,
    /// The name of the primary item.
    pub primary_item_name: Option<String>,
    /// The names of the direct supertypes.
    pub declared_super_type_names: Vec<String>,
    /// The properties that the type itself defines.
    pub declared_property_definitions: Vec<PropertyDefinitionData>,
    /// The child nodes that the type itself defines.
    pub declared_node_definitions: Vec<NodeDefinitionData>,
}

/// What the definitions of properties and child nodes have in common.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the keys of the array of upstream"
)]
#[derive(Debug, Clone)]
pub struct ItemDefinitionData {
    /// The name of the node type with this definition. A template has none.
    pub declaring_node_type: Option<String>,
    /// The name of the item, `*` for any name.
    pub name: Option<String>,
    /// Whether the repository creates the item.
    pub is_auto_created: bool,
    /// Whether the item must exist.
    pub is_mandatory: bool,
    /// Whether only the repository can change the item.
    pub is_protected: bool,
    /// What happens with the item in a new version of the parent, a constant
    /// of `OnParentVersionAction`.
    pub on_parent_version: i64,
}

/// The data of the definition of a property.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the keys of the array of upstream"
)]
#[derive(Debug, Clone)]
pub struct PropertyDefinitionData {
    /// What all definitions have.
    pub item: ItemDefinitionData,
    /// The type of the value, a constant of `PropertyType`.
    pub required_type: i64,
    /// The constraints for the value.
    pub value_constraints: Vec<String>,
    /// The values of a property that the repository creates.
    pub default_values: Vec<Value>,
    /// Whether the property has a list of values.
    pub is_multiple: bool,
    /// The operators that queries can use.
    pub available_query_operators: Vec<String>,
    /// Whether full text search finds the property.
    pub is_full_text_searchable: bool,
    /// Whether a query can sort by the property.
    pub is_query_orderable: bool,
}

/// The data of the definition of a child node.
#[derive(Debug, Clone, Default)]
pub struct NodeDefinitionData {
    /// What all definitions have.
    pub item: ItemDefinitionData,
    /// The types that the node must have. For an empty list it is
    /// `nt:base`.
    pub required_primary_type_names: Option<Vec<String>>,
    /// The type of a node that is made without a type.
    pub default_primary_type_name: Option<String>,
    /// Whether there can be many child nodes with the same name.
    pub allows_same_name_siblings: bool,
}
