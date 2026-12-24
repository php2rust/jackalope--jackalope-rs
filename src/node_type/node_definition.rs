//! Upstream: jackalope/jackalope src/Jackalope/NodeType/NodeDefinition.php

use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::node_type::{
    ItemDefinitionInterface, NodeDefinitionInterface, NodeTypeInterface, NodeTypeManagerInterface,
};

use crate::node_type::{ItemDefinition, NodeDefinitionData};

const DEFAULT_PRIMARY_NODE: &str = "nt:base";

/// The definition of a child node.
#[derive(Debug, Clone)]
pub struct NodeDefinition {
    item: ItemDefinition,
    data: NodeDefinitionData,
}

impl NodeDefinition {
    /// Makes the definition from the data of a transport.
    #[must_use]
    pub fn new(
        mut data: NodeDefinitionData,
        node_type_manager: Weak<dyn NodeTypeManagerInterface>,
    ) -> Self {
        if data
            .required_primary_type_names
            .as_ref()
            .is_none_or(Vec::is_empty)
        {
            data.required_primary_type_names = Some(vec![DEFAULT_PRIMARY_NODE.to_owned()]);
        }
        Self::from_template(data, node_type_manager)
    }

    /// The definition of a template: without required types there is no list.
    pub(super) fn from_template(
        data: NodeDefinitionData,
        node_type_manager: Weak<dyn NodeTypeManagerInterface>,
    ) -> Self {
        Self {
            item: ItemDefinition::new(data.item.clone(), node_type_manager),
            data,
        }
    }
}

impl ItemDefinitionInterface for NodeDefinition {
    fn get_declaring_node_type(&self) -> Result<Option<Arc<dyn NodeTypeInterface>>, Thrown> {
        self.item.get_declaring_node_type()
    }

    fn get_name(&self) -> Option<String> {
        self.item.get_name()
    }

    fn is_auto_created(&self) -> bool {
        self.item.is_auto_created()
    }

    fn is_mandatory(&self) -> bool {
        self.item.is_mandatory()
    }

    fn get_on_parent_version(&self) -> i64 {
        self.item.get_on_parent_version()
    }

    fn is_protected(&self) -> bool {
        self.item.is_protected()
    }
}

impl NodeDefinitionInterface for NodeDefinition {
    fn get_required_primary_types(
        &self,
    ) -> Result<Option<Vec<Arc<dyn NodeTypeInterface>>>, Thrown> {
        let names = self.data.required_primary_type_names.iter().flatten();
        names
            .map(|name| self.item.node_type(name))
            .collect::<Result<_, _>>()
            .map(Some)
    }

    fn get_required_primary_type_names(&self) -> Option<Vec<String>> {
        self.data.required_primary_type_names.clone()
    }

    fn get_default_primary_type(&self) -> Result<Option<Arc<dyn NodeTypeInterface>>, Thrown> {
        self.data
            .default_primary_type_name
            .as_deref()
            .map(|name| self.item.node_type(name))
            .transpose()
    }

    fn get_default_primary_type_name(&self) -> Option<String> {
        self.data.default_primary_type_name.clone()
    }

    fn allows_same_name_siblings(&self) -> bool {
        self.data.allows_same_name_siblings
    }
}
