//! Upstream: jackalope/jackalope src/Jackalope/Query/QOM/SameNode.php

use php2rs_phpcr_phpcr::query::qom::{ConstraintInterface, ConstraintKind, SameNodeInterface};

/// The node is the one at a path.
#[derive(Debug, Clone)]
pub struct SameNode {
    selector_name: String,
    path: String,
}

impl SameNode {
    /// Makes the object from its parts.
    #[must_use]
    pub fn new(selector_name: &str, path: &str) -> Self {
        Self {
            selector_name: selector_name.to_owned(),
            path: path.to_owned(),
        }
    }
}

impl ConstraintInterface for SameNode {
    fn kind(&self) -> ConstraintKind<'_> {
        ConstraintKind::SameNode(self)
    }
}

impl SameNodeInterface for SameNode {
    fn get_selector_name(&self) -> &str {
        &self.selector_name
    }

    fn get_path(&self) -> &str {
        &self.path
    }
}
