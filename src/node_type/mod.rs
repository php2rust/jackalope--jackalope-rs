//! The node types and the definitions of their properties and child nodes.
//!
//! Upstream: none

mod data;
mod item_definition;
mod node_definition;
mod node_definition_template;
mod node_processor;
#[expect(
    clippy::module_inception,
    reason = "the file has the name of the PHP file"
)]
mod node_type;
mod node_type_definition;
mod node_type_manager;
mod node_type_template;
mod node_type_xml_converter;
mod property_definition;
mod property_definition_template;

pub use data::{ItemDefinitionData, NodeDefinitionData, NodeTypeData, PropertyDefinitionData};
pub use item_definition::ItemDefinition;
pub use node_definition::NodeDefinition;
pub use node_definition_template::NodeDefinitionTemplate;
pub use node_processor::NodeProcessor;
pub use node_type::NodeType;
pub(crate) use node_type::{
    assert_can_add_child_node, assert_can_remove_node, assert_can_remove_property,
    assert_can_set_property,
};
pub use node_type_definition::NodeTypeDefinition;
pub use node_type_manager::{NamedNodeTypes, NodeTypeManager};
pub use node_type_template::NodeTypeTemplate;
pub use node_type_xml_converter::NodeTypeXmlConverter;
pub use property_definition::PropertyDefinition;
pub use property_definition_template::PropertyDefinitionTemplate;
