//! Upstream: jackalope/jackalope src/Jackalope/NodeType/PropertyDefinition.php

use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_phpcr_phpcr::PropertyType;
use php2rs_phpcr_phpcr::node_type::{
    ItemDefinitionInterface, NodeTypeInterface, NodeTypeManagerInterface,
    PropertyDefinitionInterface,
};

use crate::node_type::{ItemDefinition, ItemDefinitionData, PropertyDefinitionData};

/// The definition of a property.
#[derive(Debug, Clone)]
pub struct PropertyDefinition {
    item: ItemDefinition,
    data: PropertyDefinitionData,
}

impl PropertyDefinition {
    /// Makes the definition from the data of a transport.
    #[must_use]
    pub fn new(
        data: PropertyDefinitionData,
        node_type_manager: Weak<dyn NodeTypeManagerInterface>,
    ) -> Self {
        Self {
            item: ItemDefinition::new(data.item.clone(), node_type_manager),
            data,
        }
    }
}

impl ItemDefinitionInterface for PropertyDefinition {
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

impl PropertyDefinitionInterface for PropertyDefinition {
    fn get_required_type(&self) -> i64 {
        self.data.required_type
    }

    fn get_value_constraints(&self) -> Option<Vec<String>> {
        Some(self.data.value_constraints.clone())
    }

    fn get_default_values(&self) -> Option<Vec<Value>> {
        Some(self.data.default_values.clone())
    }

    fn is_multiple(&self) -> bool {
        self.data.is_multiple
    }

    fn get_available_query_operators(&self) -> Vec<String> {
        self.data.available_query_operators.clone()
    }

    fn is_full_text_searchable(&self) -> bool {
        self.data.is_full_text_searchable
    }

    fn is_query_orderable(&self) -> bool {
        self.data.is_query_orderable
    }
}

/// The data of a new template.
impl Default for PropertyDefinitionData {
    fn default() -> Self {
        Self {
            item: ItemDefinitionData::default(),
            required_type: PropertyType::STRING,
            value_constraints: Vec::new(),
            default_values: Vec::new(),
            is_multiple: false,
            available_query_operators: Vec::new(),
            is_full_text_searchable: false,
            is_query_orderable: false,
        }
    }
}
