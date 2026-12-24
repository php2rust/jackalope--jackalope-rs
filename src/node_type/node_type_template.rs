//! Upstream: jackalope/jackalope src/Jackalope/NodeType/NodeTypeTemplate.php

use std::sync::{Arc, Weak};

use php2rs_phpcr_phpcr::node_type::{
    NodeDefinitionInterface, NodeTypeDefinitionInterface, NodeTypeTemplateInterface,
    PropertyDefinitionInterface, Templates,
};
use php2rs_phpcr_phpcr::poison::IgnorePoison;

use crate::node_type::node_type_definition::forward_definition;
use crate::node_type::{NodeTypeDefinition, NodeTypeManager};

/// A definition of a node type that the user fills in.
#[derive(Debug)]
pub struct NodeTypeTemplate {
    definition: NodeTypeDefinition,
}

impl NodeTypeTemplate {
    /// Makes a template: empty, or with the values of another definition.
    #[must_use]
    pub fn new(
        node_type_manager: Weak<NodeTypeManager>,
        definition: Option<&dyn NodeTypeDefinitionInterface>,
    ) -> Self {
        let definition = match definition {
            Some(definition) => NodeTypeDefinition::from_definition(node_type_manager, definition),
            None => NodeTypeDefinition::new(node_type_manager),
        };
        Self { definition }
    }
}

forward_definition!(NodeTypeTemplate);

impl NodeTypeTemplateInterface for NodeTypeTemplate {
    fn set_name(&self, name: &str) {
        self.definition.fields.lock().ignore_poison().name = Some(name.to_owned());
    }

    fn set_declared_super_type_names(&self, names: &[String]) {
        self.definition
            .fields
            .lock()
            .ignore_poison()
            .declared_super_type_names = Some(names.to_vec());
    }

    fn set_abstract(&self, abstract_status: bool) {
        self.definition.fields.lock().ignore_poison().is_abstract = abstract_status;
    }

    fn set_mixin(&self, mixin: bool) {
        self.definition.fields.lock().ignore_poison().is_mixin = mixin;
    }

    fn set_orderable_child_nodes(&self, orderable: bool) {
        self.definition
            .fields
            .lock()
            .ignore_poison()
            .has_orderable_child_nodes = orderable;
    }

    fn set_primary_item_name(&self, name: &str) {
        self.definition
            .fields
            .lock()
            .ignore_poison()
            .primary_item_name = Some(name.to_owned());
    }

    fn set_queryable(&self, queryable: bool) {
        self.definition.fields.lock().ignore_poison().is_queryable = queryable;
    }

    fn get_property_definition_templates(&self) -> Templates<dyn PropertyDefinitionInterface> {
        let mut fields = self.definition.fields.lock().ignore_poison();
        fields
            .declared_property_definitions
            .get_or_insert_default()
            .clone()
    }

    fn get_node_definition_templates(&self) -> Templates<dyn NodeDefinitionInterface> {
        let mut fields = self.definition.fields.lock().ignore_poison();
        fields
            .declared_node_definitions
            .get_or_insert_default()
            .clone()
    }
}
