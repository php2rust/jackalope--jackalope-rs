//! Upstream: jackalope/jackalope src/Jackalope/Query/QOM/NodeLocalName.php

use php2rs_phpcr_phpcr::query::qom::{
    DynamicOperandInterface, NodeLocalNameInterface, OperandInterface, OperandKind,
};

/// The name of the node without its namespace prefix.
#[derive(Debug, Clone)]
pub struct NodeLocalName {
    selector_name: String,
}

impl NodeLocalName {
    /// Makes the object from its parts.
    #[must_use]
    pub fn new(selector_name: &str) -> Self {
        Self {
            selector_name: selector_name.to_owned(),
        }
    }
}

impl OperandInterface for NodeLocalName {
    fn kind(&self) -> OperandKind<'_> {
        OperandKind::NodeLocalName(self)
    }
}

impl DynamicOperandInterface for NodeLocalName {}

impl NodeLocalNameInterface for NodeLocalName {
    fn get_selector_name(&self) -> &str {
        &self.selector_name
    }
}
