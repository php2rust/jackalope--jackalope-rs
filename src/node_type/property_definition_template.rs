//! Upstream: jackalope/jackalope src/Jackalope/NodeType/PropertyDefinitionTemplate.php

use std::sync::{Arc, Mutex, Weak};

use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_phpcr_phpcr::node_type::{
    ItemDefinitionInterface, NodeTypeInterface, NodeTypeManagerInterface,
    PropertyDefinitionInterface, PropertyDefinitionTemplateInterface,
};
use php2rs_phpcr_phpcr::poison::IgnorePoison;

use crate::node_type::{PropertyDefinition, PropertyDefinitionData};

/// A definition of a property that the user fills in.
///
/// A template belongs to no node type yet, so
/// `get_declaring_node_type()` gives `None`. Upstream has an error of PHP
/// there.
#[derive(Debug)]
pub struct PropertyDefinitionTemplate {
    data: Mutex<PropertyDefinitionData>,
    node_type_manager: Weak<dyn NodeTypeManagerInterface>,
}

impl PropertyDefinitionTemplate {
    /// Makes an empty template.
    #[must_use]
    pub fn new(node_type_manager: Weak<dyn NodeTypeManagerInterface>) -> Self {
        Self {
            data: Mutex::default(),
            node_type_manager,
        }
    }

    /// The definition with the values that the template has now.
    fn definition(&self) -> PropertyDefinition {
        let data = self.data.lock().ignore_poison().clone();
        PropertyDefinition::new(data, Weak::clone(&self.node_type_manager))
    }
}

impl ItemDefinitionInterface for PropertyDefinitionTemplate {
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

impl PropertyDefinitionInterface for PropertyDefinitionTemplate {
    fn get_required_type(&self) -> i64 {
        self.definition().get_required_type()
    }

    fn get_value_constraints(&self) -> Option<Vec<String>> {
        self.definition().get_value_constraints()
    }

    fn get_default_values(&self) -> Option<Vec<Value>> {
        self.definition().get_default_values()
    }

    fn is_multiple(&self) -> bool {
        self.definition().is_multiple()
    }

    fn get_available_query_operators(&self) -> Vec<String> {
        self.definition().get_available_query_operators()
    }

    fn is_full_text_searchable(&self) -> bool {
        self.definition().is_full_text_searchable()
    }

    fn is_query_orderable(&self) -> bool {
        self.definition().is_query_orderable()
    }
}

impl PropertyDefinitionTemplateInterface for PropertyDefinitionTemplate {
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

    fn set_required_type(&self, r#type: i64) {
        self.data.lock().ignore_poison().required_type = r#type;
    }

    fn set_value_constraints(&self, constraints: &[String]) {
        self.data.lock().ignore_poison().value_constraints = constraints.to_vec();
    }

    fn set_default_values(&self, default_values: &[Value]) {
        self.data.lock().ignore_poison().default_values = default_values.to_vec();
    }

    fn set_multiple(&self, multiple: bool) {
        self.data.lock().ignore_poison().is_multiple = multiple;
    }

    fn set_available_query_operators(&self, operators: &[String]) {
        self.data.lock().ignore_poison().available_query_operators = operators.to_vec();
    }

    fn set_full_text_searchable(&self, full_text_searchable: bool) {
        self.data.lock().ignore_poison().is_full_text_searchable = full_text_searchable;
    }

    fn set_query_orderable(&self, query_orderable: bool) {
        self.data.lock().ignore_poison().is_query_orderable = query_orderable;
    }
}
