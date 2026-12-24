//! Upstream: jackalope/jackalope src/Jackalope/NodeType/NodeTypeDefinition.php

use std::sync::{Arc, Mutex, Weak};

use php2rs_compatibility_tools::dom::{Document, NodeId};
use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::node_type::{
    NodeDefinitionInterface, NodeTypeDefinitionInterface, NodeTypeManagerInterface,
    PropertyDefinitionInterface, Templates,
};
use php2rs_phpcr_phpcr::poison::IgnorePoison;

use crate::FactoryInterface;
use crate::node_type::{NodeTypeData, NodeTypeManager, NodeTypeXmlConverter};

const NAME_NT_BASE: &str = "nt:base";

/// The definition of a node type.
///
/// Upstream has one constructor for all forms of data. Here each form has
/// its own.
#[derive(Debug)]
pub struct NodeTypeDefinition {
    node_type_manager: Weak<NodeTypeManager>,
    pub(super) fields: Mutex<Fields>,
}

/// The values of a definition. Only a template changes them.
#[expect(clippy::struct_excessive_bools, reason = "the fields of upstream")]
#[derive(Debug, Clone)]
pub(super) struct Fields {
    pub(super) name: Option<String>,
    pub(super) is_abstract: bool,
    pub(super) is_mixin: bool,
    pub(super) is_queryable: bool,
    pub(super) has_orderable_child_nodes: bool,
    pub(super) primary_item_name: Option<String>,
    pub(super) declared_super_type_names: Option<Vec<String>>,
    pub(super) declared_property_definitions: Option<Templates<dyn PropertyDefinitionInterface>>,
    pub(super) declared_node_definitions: Option<Templates<dyn NodeDefinitionInterface>>,
}

impl Default for Fields {
    fn default() -> Self {
        Self {
            name: None,
            is_abstract: false,
            is_mixin: false,
            is_queryable: true,
            has_orderable_child_nodes: false,
            primary_item_name: None,
            declared_super_type_names: None,
            declared_property_definitions: None,
            declared_node_definitions: None,
        }
    }
}

impl NodeTypeDefinition {
    /// Makes an empty definition.
    #[must_use]
    pub fn new(node_type_manager: Weak<NodeTypeManager>) -> Self {
        Self::from_fields(node_type_manager, Fields::default())
    }

    const fn from_fields(node_type_manager: Weak<NodeTypeManager>, fields: Fields) -> Self {
        Self {
            node_type_manager,
            fields: Mutex::new(fields),
        }
    }

    /// Makes the definition from the data of a transport.
    #[must_use]
    pub fn from_data(
        factory: &Arc<dyn FactoryInterface>,
        node_type_manager: Weak<NodeTypeManager>,
        data: NodeTypeData,
    ) -> Self {
        let manager: Weak<dyn NodeTypeManagerInterface> = Weak::clone(&node_type_manager) as _;
        let properties = data
            .declared_property_definitions
            .into_iter()
            .map(|definition| factory.property_definition(definition, Weak::clone(&manager)))
            .collect();
        let nodes = data
            .declared_node_definitions
            .into_iter()
            .map(|definition| factory.node_definition(definition, Weak::clone(&manager)))
            .collect();
        let fields = Fields {
            name: Some(data.name),
            is_abstract: data.is_abstract,
            is_mixin: data.is_mixin,
            is_queryable: data.is_queryable,
            has_orderable_child_nodes: data.has_orderable_child_nodes,
            primary_item_name: data.primary_item_name.filter(|name| !name.is_empty()),
            declared_super_type_names: Some(data.declared_super_type_names),
            declared_property_definitions: Some(Templates::new(properties)),
            declared_node_definitions: Some(Templates::new(nodes)),
        };
        Self::from_fields(node_type_manager, fields)
    }

    /// Makes a copy of another definition.
    #[must_use]
    pub fn from_definition(
        node_type_manager: Weak<NodeTypeManager>,
        definition: &dyn NodeTypeDefinitionInterface,
    ) -> Self {
        let properties = definition.get_declared_property_definitions();
        let nodes = definition.get_declared_child_node_definitions();
        let fields = Fields {
            name: definition.get_name(),
            is_abstract: definition.is_abstract(),
            is_mixin: definition.is_mixin(),
            is_queryable: definition.is_queryable(),
            has_orderable_child_nodes: definition.has_orderable_child_nodes(),
            primary_item_name: definition.get_primary_item_name(),
            declared_super_type_names: Some(definition.get_declared_supertype_names()),
            declared_property_definitions: Some(Templates::new(properties.unwrap_or_default())),
            declared_node_definitions: Some(Templates::new(nodes.unwrap_or_default())),
        };
        Self::from_fields(node_type_manager, fields)
    }

    /// Makes the definition from a `nodeType` element.
    pub fn from_xml(
        factory: &Arc<dyn FactoryInterface>,
        node_type_manager: Weak<NodeTypeManager>,
        document: &Document,
        node: NodeId,
    ) -> Result<Self, Thrown> {
        let data = NodeTypeXmlConverter.get_node_type_definition_from_xml(document, node)?;
        Ok(Self::from_data(factory, node_type_manager, data))
    }

    /// The manager of the node types.
    pub(super) const fn node_type_manager(&self) -> &Weak<NodeTypeManager> {
        &self.node_type_manager
    }
}

impl NodeTypeDefinitionInterface for NodeTypeDefinition {
    fn get_name(&self) -> Option<String> {
        self.fields.lock().ignore_poison().name.clone()
    }

    fn get_declared_supertype_names(&self) -> Vec<String> {
        let names = self
            .fields
            .lock()
            .ignore_poison()
            .declared_super_type_names
            .clone();
        names.unwrap_or_else(|| vec![NAME_NT_BASE.to_owned()])
    }

    fn is_abstract(&self) -> bool {
        self.fields.lock().ignore_poison().is_abstract
    }

    fn is_mixin(&self) -> bool {
        self.fields.lock().ignore_poison().is_mixin
    }

    fn has_orderable_child_nodes(&self) -> bool {
        self.fields.lock().ignore_poison().has_orderable_child_nodes
    }

    fn is_queryable(&self) -> bool {
        self.fields.lock().ignore_poison().is_queryable
    }

    fn get_primary_item_name(&self) -> Option<String> {
        self.fields.lock().ignore_poison().primary_item_name.clone()
    }

    fn get_declared_property_definitions(
        &self,
    ) -> Option<Vec<Arc<dyn PropertyDefinitionInterface>>> {
        let definitions = {
            let fields = self.fields.lock().ignore_poison();
            fields.declared_property_definitions.clone()
        };
        definitions.as_ref().map(Templates::to_vec)
    }

    fn get_declared_child_node_definitions(&self) -> Option<Vec<Arc<dyn NodeDefinitionInterface>>> {
        let definitions = {
            let fields = self.fields.lock().ignore_poison();
            fields.declared_node_definitions.clone()
        };
        definitions.as_ref().map(Templates::to_vec)
    }
}

/// `NodeTypeDefinitionInterface` for a class that extends
/// `NodeTypeDefinition` upstream, and has it in the field `definition` here.
macro_rules! forward_definition {
    ($class:ty) => {
        impl NodeTypeDefinitionInterface for $class {
            fn get_name(&self) -> Option<String> {
                self.definition.get_name()
            }

            fn get_declared_supertype_names(&self) -> Vec<String> {
                self.definition.get_declared_supertype_names()
            }

            fn is_abstract(&self) -> bool {
                self.definition.is_abstract()
            }

            fn is_mixin(&self) -> bool {
                self.definition.is_mixin()
            }

            fn has_orderable_child_nodes(&self) -> bool {
                self.definition.has_orderable_child_nodes()
            }

            fn is_queryable(&self) -> bool {
                self.definition.is_queryable()
            }

            fn get_primary_item_name(&self) -> Option<String> {
                self.definition.get_primary_item_name()
            }

            fn get_declared_property_definitions(
                &self,
            ) -> Option<Vec<Arc<dyn PropertyDefinitionInterface>>> {
                self.definition.get_declared_property_definitions()
            }

            fn get_declared_child_node_definitions(
                &self,
            ) -> Option<Vec<Arc<dyn NodeDefinitionInterface>>> {
                self.definition.get_declared_child_node_definitions()
            }
        }
    };
}
pub(super) use forward_definition;
