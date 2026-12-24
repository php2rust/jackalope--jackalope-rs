//! Upstream: jackalope/jackalope src/Jackalope/Query/QOM/NodeName.php

use php2rs_phpcr_phpcr::query::qom::{
    DynamicOperandInterface, NodeNameInterface, OperandInterface, OperandKind,
};

/// The name of the node.
#[derive(Debug, Clone)]
pub struct NodeName {
    selector_name: String,
}

impl NodeName {
    /// Makes the object from its parts.
    #[must_use]
    pub fn new(selector_name: &str) -> Self {
        Self {
            selector_name: selector_name.to_owned(),
        }
    }
}

impl OperandInterface for NodeName {
    fn kind(&self) -> OperandKind<'_> {
        OperandKind::NodeName(self)
    }
}

impl DynamicOperandInterface for NodeName {}

impl NodeNameInterface for NodeName {
    fn get_selector_name(&self) -> &str {
        &self.selector_name
    }
}
