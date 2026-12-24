//! Upstream: jackalope/jackalope src/Jackalope/NodeType/NodeDefinitionTemplate.php

use std::sync::{Arc, Mutex, Weak};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_phpcr_phpcr::node_type::{
    ItemDefinitionInterface, NodeDefinitionInterface, NodeDefinitionTemplateInterface,
    NodeTypeInterface, NodeTypeManagerInterface,
};
use php2rs_phpcr_phpcr::poison::IgnorePoison;

use crate::node_type::{NodeDefinition, NodeDefinitionData};

/// A definition of a child node that the user fills in.
///
/// A template belongs to no node type yet, so
/// `get_declaring_node_type()` gives `None`. Upstream has an error of PHP
/// there.
#[derive(Debug)]
pub struct NodeDefinitionTemplate {
    data: Mutex<NodeDefinitionData>,
    node_type_manager: Weak<dyn NodeTypeManagerInterface>,
}

impl NodeDefinitionTemplate {
    /// Makes an empty template.
    #[must_use]
    pub fn new(node_type_manager: Weak<dyn NodeTypeManagerInterface>) -> Self {
        Self {
            data: Mutex::default(),
            node_type_manager,
        }
    }

    /// The definition with the values that the template has now.
    fn definition(&self) -> NodeDefinition {
        let data = self.data.lock().ignore_poison().clone();
        NodeDefinition::from_template(data, Weak::clone(&self.node_type_manager))
    }
}

impl ItemDefinitionInterface for NodeDefinitionTemplate {
    fn get_declaring_node_type(&self) -> Result<Option<Arc<dyn NodeTypeInterface>>, Thrown> {
        self.definition().get_declaring_node_type()
    }

    fn get_name(&self) -> Option<String> {
        self.definition().get_name()
    }

    fn is_auto_created(&self) -> bool {
        self.definition().is_auto_created()
    }

    fn is_mandatory(&self) -> bool {
        self.definition().is_mandatory()
    }

    fn get_on_parent_version(&self) -> i64 {
        self.definition().get_on_parent_version()
    }

    fn is_protected(&self) -> bool {
        self.definition().is_protected()
    }
}

impl NodeDefinitionInterface for NodeDefinitionTemplate {
    fn get_required_primary_types(
        &self,
    ) -> Result<Option<Vec<Arc<dyn NodeTypeInterface>>>, Thrown> {
        self.definition().get_required_primary_types()
    }

    fn get_required_primary_type_names(&self) -> Option<Vec<String>> {
        self.definition().get_required_primary_type_names()
    }

    fn get_default_primary_type(&self) -> Result<Option<Arc<dyn NodeTypeInterface>>, Thrown> {
        self.definition().get_default_primary_type()
    }

    fn get_default_primary_type_name(&self) -> Option<String> {
        self.definition().get_default_primary_type_name()
    }

    fn allows_same_name_siblings(&self) -> bool {
        self.definition().allows_same_name_siblings()
    }
}

impl NodeDefinitionTemplateInterface for NodeDefinitionTemplate {
    fn set_name(&self, name: &str) {
        self.data.lock().ignore_poison().item.name = Some(name.to_owned());
    }

    fn set_auto_created(&self, auto_created: bool) {
        self.data.lock().ignore_poison().item.is_auto_created = auto_created;
    }

    fn set_mandatory(&self, mandatory: bool) {
        self.data.lock().ignore_poison().item.is_mandatory = mandatory;
    }

    fn set_on_parent_version(&self, opv: i64) {
        self.data.lock().ignore_poison().item.on_parent_version = opv;
    }

    fn set_protected(&self, protected_status: bool) {
        self.data.lock().ignore_poison().item.is_protected = protected_status;
    }

    fn set_required_primary_type_names(&self, required_primary_type_names: &[String]) {
        self.data.lock().ignore_poison().required_primary_type_names =
            Some(required_primary_type_names.to_vec());
    }

    fn set_default_primary_type_name(&self, default_primary_type_name: Option<&str>) {
        self.data.lock().ignore_poison().default_primary_type_name =
            default_primary_type_name.map(str::to_owned);
    }

    fn set_same_name_siblings(&self, allow_same_name_siblings: bool) {
        self.data.lock().ignore_poison().allows_same_name_siblings = allow_same_name_siblings;
    }
}
