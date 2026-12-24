//! Upstream: jackalope/jackalope src/Jackalope/NodeType/ItemDefinition.php

use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::node_type::{
    ItemDefinitionInterface, NodeTypeInterface, NodeTypeManagerInterface,
};
use php2rs_phpcr_phpcr::version::OnParentVersionAction;

use crate::node_type::ItemDefinitionData;
use crate::support::alive;

/// What the definitions of properties and child nodes have in common.
#[derive(Debug, Clone)]
pub struct ItemDefinition {
    data: ItemDefinitionData,
    node_type_manager: Weak<dyn NodeTypeManagerInterface>,
}

impl ItemDefinition {
    /// Makes the definition from the data of a transport.
    #[must_use]
    pub fn new(
        data: ItemDefinitionData,
        node_type_manager: Weak<dyn NodeTypeManagerInterface>,
    ) -> Self {
        Self {
            data,
            node_type_manager,
        }
    }

    /// The node type with this name.
    pub(super) fn node_type(&self, name: &str) -> Result<Arc<dyn NodeTypeInterface>, Thrown> {
        alive(&self.node_type_manager)?.get_node_type(name)
    }
}

impl ItemDefinitionInterface for ItemDefinition {
    fn get_declaring_node_type(&self) -> Result<Option<Arc<dyn NodeTypeInterface>>, Thrown> {
        self.data
            .declaring_node_type
            .as_deref()
            .map(|name| self.node_type(name))
            .transpose()
    }

    fn get_name(&self) -> Option<String> {
        self.data.name.clone()
    }

    fn is_auto_created(&self) -> bool {
        self.data.is_auto_created
    }

    fn is_mandatory(&self) -> bool {
        self.data.is_mandatory
    }

    fn get_on_parent_version(&self) -> i64 {
        self.data.on_parent_version
    }

    fn is_protected(&self) -> bool {
        self.data.is_protected
    }
}

/// The data of a new template.
impl Default for ItemDefinitionData {
    fn default() -> Self {
        Self {
            declaring_node_type: None,
            name: None,
            is_auto_created: false,
            is_mandatory: false,
            is_protected: false,
            on_parent_version: OnParentVersionAction::COPY,
        }
    }
}
