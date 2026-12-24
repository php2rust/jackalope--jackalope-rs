//! Upstream: jackalope/jackalope src/Jackalope/Query/QOM/Selector.php

use php2rs_phpcr_phpcr::query::qom::{SelectorInterface, SourceInterface, SourceKind};

/// The nodes of one node type.
#[derive(Debug, Clone)]
pub struct Selector {
    selector_name: String,
    node_type_name: String,
}

impl Selector {
    /// Makes the object from its parts.
    #[must_use]
    pub fn new(selector_name: &str, node_type_name: &str) -> Self {
        Self {
            selector_name: selector_name.to_owned(),
            node_type_name: node_type_name.to_owned(),
        }
    }
}

impl SourceInterface for Selector {
    fn kind(&self) -> SourceKind<'_> {
        SourceKind::Selector(self)
    }
}

impl SelectorInterface for Selector {
    fn get_selector_name(&self) -> &str {
        &self.selector_name
    }

    fn get_node_type_name(&self) -> &str {
        &self.node_type_name
    }
}
