//! Upstream: jackalope/jackalope src/Jackalope/Query/QOM/ChildNodeConstraint.php

use php2rs_phpcr_phpcr::query::qom::{ChildNodeInterface, ConstraintInterface, ConstraintKind};

/// The node is a child of the node at a path.
#[derive(Debug, Clone)]
pub struct ChildNodeConstraint {
    selector_name: String,
    parent_path: String,
}

impl ChildNodeConstraint {
    /// Makes the object from its parts.
    #[must_use]
    pub fn new(selector_name: &str, parent_path: &str) -> Self {
        Self {
            selector_name: selector_name.to_owned(),
            parent_path: parent_path.to_owned(),
        }
    }
}

impl ConstraintInterface for ChildNodeConstraint {
    fn kind(&self) -> ConstraintKind<'_> {
        ConstraintKind::ChildNode(self)
    }
}

impl ChildNodeInterface for ChildNodeConstraint {
    fn get_selector_name(&self) -> &str {
        &self.selector_name
    }

    fn get_parent_path(&self) -> &str {
        &self.parent_path
    }
}
